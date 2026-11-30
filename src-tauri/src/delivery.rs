//! Bounded delivery window; acknowledgements never change domain/event cursors.
use crate::events::BridgeEvent;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
const WINDOW: u64 = 8;
const MAX_MESSAGE_BYTES: usize = 65536;
#[derive(Serialize)]
pub struct Delivery {
    subscription_id: String,
    delivery_id: u64,
    event: BridgeEvent,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum SubscriptionRequest {
    Stop,
    Start {
        channel: tauri::ipc::JavaScriptChannelId,
    },
    Acknowledge {
        subscription_id: String,
        delivery_id: u64,
    },
}
#[derive(Default)]
struct Counts {
    sent: u64,
    acknowledged: u64,
    stopped: bool,
    terminal: bool,
}
pub struct Flow {
    id: String,
    counts: Mutex<Counts>,
    changed: Notify,
}
impl Flow {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            id: uuid::Uuid::new_v4().to_string(),
            counts: Mutex::new(Counts::default()),
            changed: Notify::new(),
        })
    }
    pub fn acknowledge(&self, id: &str, delivery: u64) -> Result<(), &'static str> {
        if id != self.id {
            return Ok(());
        }
        let mut c = self.counts.lock().expect("delivery counts poisoned");
        if delivery > c.sent {
            return Err("invalid_delivery_id");
        }
        if delivery > c.acknowledged {
            c.acknowledged = delivery;
            #[cfg(feature = "scaffold-smoke")]
            eprintln!("SMOKE main_delivery_acknowledged");
            self.changed.notify_one();
        }
        Ok(())
    }
    pub fn stop(&self) {
        self.counts
            .lock()
            .expect("delivery counts poisoned")
            .stopped = true;
        self.changed.notify_one();
    }
    async fn reserve(&self) -> Result<u64, &'static str> {
        tokio::time::timeout(std::time::Duration::from_secs(1), async {
            loop {
                {
                    let mut c = self.counts.lock().expect("delivery counts poisoned");
                    if c.stopped {
                        return Err("delivery_stopped");
                    }
                    if c.sent - c.acknowledged < WINDOW {
                        c.sent = c.sent.checked_add(1).ok_or("delivery_limit")?;
                        return Ok(c.sent);
                    }
                }
                self.changed.notified().await;
            }
        })
        .await
        .map_err(|_| "delivery_timeout")?
    }
    pub async fn send(
        &self,
        channel: &tauri::ipc::Channel<Delivery>,
        event: BridgeEvent,
    ) -> Result<(), &'static str> {
        let delivery = Delivery {
            subscription_id: self.id.clone(),
            delivery_id: self.reserve().await?,
            event,
        };
        if serde_json::to_vec(&delivery)
            .map_err(|_| "invalid_delivery")?
            .len()
            > MAX_MESSAGE_BYTES
        {
            self.stop();
            return Err("delivery_limit");
        }
        channel.send(delivery).map_err(|_| "channel_closed")
    }

    /// A full HTTP page can exceed the channel's encoded byte limit.
    pub async fn send_snapshot_page(
        &self,
        channel: &tauri::ipc::Channel<Delivery>,
        instance_id: &str,
        session_id: &str,
        jobs: Vec<crate::bridge::Job>,
        mut first: bool,
    ) -> Result<(), &'static str> {
        let snapshot = |jobs, first| BridgeEvent::JobSnapshot {
            instance_id: instance_id.into(),
            session_id: session_id.into(),
            jobs,
            first,
            complete: false,
        };
        let overhead = serde_json::to_vec(&Delivery {
            subscription_id: self.id.clone(),
            delivery_id: u64::MAX,
            event: snapshot(Vec::new(), false),
        })
        .map_err(|_| "invalid_delivery")?
        .len();
        let mut chunk = Vec::new();
        let mut bytes = overhead;
        for job in jobs {
            let size = serde_json::to_vec(&job)
                .map_err(|_| "invalid_delivery")?
                .len();
            if overhead + size > MAX_MESSAGE_BYTES {
                return Err("delivery_limit");
            }
            if bytes + size + usize::from(!chunk.is_empty()) > MAX_MESSAGE_BYTES {
                self.send(channel, snapshot(std::mem::take(&mut chunk), first))
                    .await?;
                bytes = overhead;
                first = false;
            }
            bytes += size + usize::from(!chunk.is_empty());
            chunk.push(job);
        }
        self.send(channel, snapshot(chunk, first)).await
    }
    /// One reserved control message ends a stalled stream even at a full window.
    pub fn disconnected(&self, channel: &tauri::ipc::Channel<Delivery>) {
        let mut c = self.counts.lock().expect("delivery counts poisoned");
        if c.stopped || c.terminal {
            return;
        }
        c.terminal = true;
        c.stopped = true;
        if let Some(next) = c.sent.checked_add(1) {
            c.sent = next;
            let _ = channel.send(Delivery {
                subscription_id: self.id.clone(),
                delivery_id: next,
                event: BridgeEvent::Disconnected,
            });
        }
        self.changed.notify_one();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(start_paused = true)]
    async fn full_window_times_out_without_adding_unbounded_messages() {
        let flow = Flow::new();
        for id in 1..=8 {
            assert_eq!(flow.reserve().await, Ok(id));
        }
        assert_eq!(flow.reserve().await, Err("delivery_timeout"));
        assert_eq!(flow.counts.lock().unwrap().sent, 8);
        flow.acknowledge(&flow.id, 4).unwrap();
        for id in 9..=12 {
            assert_eq!(flow.reserve().await, Ok(id));
        }
        assert_eq!(flow.reserve().await, Err("delivery_timeout"));
    }
    #[tokio::test]
    async fn duplicate_foreign_and_future_acknowledgements_cannot_expand_window() {
        let flow = Flow::new();
        flow.reserve().await.unwrap();
        flow.acknowledge("old-subscription", u64::MAX).unwrap();
        assert_eq!(flow.acknowledge(&flow.id, 2), Err("invalid_delivery_id"));
        flow.acknowledge(&flow.id, 1).unwrap();
        flow.acknowledge(&flow.id, 1).unwrap();
        assert_eq!(flow.counts.lock().unwrap().acknowledged, 1);
        flow.stop();
        assert_eq!(flow.reserve().await, Err("delivery_stopped"));
    }
}

#[cfg(test)]
mod channel_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[tokio::test]
    async fn one_reserved_terminal_message_ends_a_full_unacknowledged_channel() {
        let received = Arc::new(AtomicUsize::new(0));
        let count = received.clone();
        let channel = tauri::ipc::Channel::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });
        let flow = Flow::new();
        for _ in 0..8 {
            flow.send(&channel, BridgeEvent::Disconnected)
                .await
                .unwrap();
        }
        flow.disconnected(&channel);
        flow.disconnected(&channel);
        assert_eq!(received.load(Ordering::Relaxed), 9);
        assert_eq!(flow.reserve().await, Err("delivery_stopped"));
    }
    #[tokio::test]
    async fn large_job_pages_keep_every_record_and_emit_first_once() {
        let ids = Arc::new(Mutex::new(Vec::new()));
        let received = ids.clone();
        let messages = Arc::new(AtomicUsize::new(0));
        let count = messages.clone();
        let channel = tauri::ipc::Channel::new(move |body: tauri::ipc::InvokeResponseBody| {
            let tauri::ipc::InvokeResponseBody::Json(body) = body else {
                panic!("snapshot is JSON");
            };
            assert!(body.len() <= MAX_MESSAGE_BYTES);
            let value: serde_json::Value = serde_json::from_str(&body).unwrap();
            let event = &value["event"];
            assert_eq!(event["first"], count.fetch_add(1, Ordering::Relaxed) == 0);
            assert_eq!(event["complete"], false);
            for job in event["jobs"].as_array().unwrap() {
                received.lock().unwrap().push((
                    job["id"].as_str().unwrap().to_owned(),
                    job["completion_order"].as_u64().unwrap(),
                ));
            }
            Ok(())
        });
        let jobs = (0..200)
            .map(|i| {
                let id = format!("{i:064}");
                let token = "w".repeat(64);
                serde_json::from_value(serde_json::json!({
                    "id":id, "sequence":2, "state":"succeeded", "kind":"chat",
                    "lane":"agent", "origin":{"chat_id":token}, "completion_order":200-i,
                    "progress":{
                        "kind":"chat", "job_id":id, "request_id":token, "instance_id":token,
                        "session_id":token, "chat_id":token, "origin_date":null, "profile_id":token,
                        "locale":"en-US", "phase":"finished", "elapsed_ms":2000,
                        "last_agent_activity_at":null, "cancellation_requested":false, "error_code":null
                    }
                }))
                .unwrap()
            })
            .collect();
        Flow::new()
            .send_snapshot_page(&channel, &"w".repeat(64), &"w".repeat(64), jobs, true)
            .await
            .unwrap();
        assert!(messages.load(Ordering::Relaxed) > 1);
        assert_eq!(
            *ids.lock().unwrap(),
            (0..200)
                .map(|i| (format!("{i:064}"), 200 - i))
                .collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn encoded_message_size_is_checked_before_channel_send() {
        let received = Arc::new(AtomicUsize::new(0));
        let count = received.clone();
        let channel = tauri::ipc::Channel::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });
        let flow = Flow::new();
        let event = BridgeEvent::JobSnapshot {
            instance_id: "i".into(),
            session_id: "s".into(),
            jobs: vec![crate::bridge::Job {
                id: "x".repeat(65536),
                sequence: 1,
                state: crate::bridge::JobState::Running,
                kind: crate::bridge::JobKind::Chat,
                lane: Some(crate::bridge::Lane::Agent),
                origin: None,
                error_code: None,
                progress: None,
                queue_position: None,
                completion_order: None,
            }],
            first: true,
            complete: true,
        };
        assert_eq!(flow.send(&channel, event).await, Err("delivery_limit"));
        assert_eq!(received.load(Ordering::Relaxed), 0);
    }
}
