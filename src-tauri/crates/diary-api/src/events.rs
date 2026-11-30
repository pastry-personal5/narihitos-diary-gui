//! The server-sent event stream: replay, reconciliation and resync.
use super::jobs::JobDto;
use super::*;

pub(crate) async fn events(State(s): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    let id = match session(&headers) {
        Ok(id) => id.to_owned(),
        Err(e) => return app_error(e),
    };
    let after = match header(&headers, "last-event-id") {
        Some(v) => match v.parse::<u64>() {
            Ok(n) => n,
            Err(_) => return failure(StatusCode::BAD_REQUEST, "invalid_cursor"),
        },
        None => 0,
    };
    let instance = header(&headers, "x-diary-instance")
        .unwrap_or(&s.instance_id)
        .to_owned();
    if let Err(e) = s
        .coordinator
        .lock()
        .expect("coordinator poisoned")
        .list(&id, s.now(), None, 1)
    {
        return app_error(e);
    }
    let permit = match s.sse_slots.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return failure(StatusCode::TOO_MANY_REQUESTS, "stream_limit"),
    };
    let reconcile = header(&headers, "x-diary-reconcile") == Some("1");
    let start = s.authentic_epoch.load(std::sync::atomic::Ordering::SeqCst);
    let stream = futures_util::stream::unfold(
        (s, id, instance, after, false, permit, start, !reconcile),
        |(s, id, instance, mut after, done, permit, mut seen, ready)| async move {
            if done {
                return None;
            }
            loop {
                let epoch = s.authentic_epoch.load(std::sync::atomic::Ordering::SeqCst);
                if epoch != seen {
                    seen = epoch;
                    // No id, no path, no content: the receiver always rescans.
                    return Some((
                        Ok::<_, Infallible>(
                            SseEvent::default().event("authentic_changed").data("{}"),
                        ),
                        (s, id, instance, after, false, permit, seen, ready),
                    ));
                }
                let replay = s
                    .coordinator
                    .lock()
                    .expect("coordinator poisoned")
                    .next_event(&id, s.now(), &instance, after);
                match replay {
                    Err(_) => return None,
                    Ok(Replay::ResyncRequired) => {
                        return Some((
                            Ok::<_, Infallible>(
                                SseEvent::default().event("resync_required").data("{}"),
                            ),
                            (s, id, instance, after, true, permit, seen, ready),
                        ));
                    }
                    Ok(Replay::Events(events)) => {
                        if let Some(event) = events.first() {
                            after = event.event_id;
                            let data = json!({"instance_id":event.instance_id,"session_id":event.session_id,"event_id":event.event_id,"job_id":event.job.id,"job_sequence":event.job.sequence,"kind":event.kind.as_str(),"payload":JobDto::from(event.job.clone())});
                            let item = SseEvent::default()
                                .id(after.to_string())
                                .event(event.kind.as_str())
                                .json_data(data)
                                .expect("fixed DTO");
                            return Some((
                                Ok(item),
                                (s, id, instance, after, false, permit, seen, ready),
                            ));
                        }
                        if !ready {
                            return Some((
                                Ok(SseEvent::default().event("replay_complete").data("{}")),
                                (s, id, instance, after, false, permit, seen, true),
                            ));
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        },
    );
    let mut response = Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response();
    if reconcile {
        response
            .headers_mut()
            .insert("x-diary-reconcile", "1".parse().expect("fixed header"));
    }
    response
}
