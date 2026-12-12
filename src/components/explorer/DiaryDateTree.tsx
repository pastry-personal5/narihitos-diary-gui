import { useEffect, useRef, useState, type Ref } from "react";

type DiaryDate = { date: string; problem?: string | null };

function groupDates(items: readonly DiaryDate[]) {
  const years = new Map<string, Map<string, DiaryDate[]>>();
  for (const item of items) {
    const year = item.date.slice(0, 4);
    const month = item.date.slice(0, 7);
    let months = years.get(year);
    if (!months) {
      months = new Map();
      years.set(year, months);
    }
    let days = months.get(month);
    if (!days) {
      days = [];
      months.set(month, days);
    }
    days.push(item);
  }
  return years;
}

function BranchButton({
  label,
  expanded,
  onClick,
  buttonRef,
}: {
  label: string;
  expanded: boolean;
  onClick: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
}) {
  return (
    <button
      ref={buttonRef}
      type="button"
      aria-expanded={expanded}
      onClick={onClick}
    >
      <span className="diary-date-chevron" aria-hidden="true" />
      {label}
    </button>
  );
}

export function DiaryDateTree({
  active,
  today,
  items,
  label,
  onOpen,
  loadNextPage,
}: {
  active: boolean;
  today: string | undefined;
  items: readonly DiaryDate[];
  label: string;
  onOpen: (date: string) => void;
  loadNextPage?: () => void;
}) {
  const [initialMonth, setInitialMonth] = useState<string>();
  const [choices, setChoices] = useState<Record<string, boolean>>({});
  const initialYear = initialMonth?.slice(0, 4);
  const initialMonthButton = useRef<HTMLButtonElement>(null);
  const revealed = useRef(false);

  if (active && today && !initialMonth) setInitialMonth(today.slice(0, 7));

  const years = active ? groupDates(items) : null;
  const initialYearOpen =
    !!initialYear &&
    !!initialMonth &&
    (choices[initialYear] ?? years?.get(initialYear)?.has(initialMonth));
  const lastMonth = items.at(-1)?.date.slice(0, 7);
  useEffect(() => {
    if (!active || !initialMonth || revealed.current) return;
    if (initialYearOpen && initialMonthButton.current) {
      initialMonthButton.current.scrollIntoView?.({ block: "nearest" });
      revealed.current = true;
    } else if (lastMonth && lastMonth < initialMonth) {
      loadNextPage?.();
    }
  }, [active, initialMonth, initialYearOpen, lastMonth, loadNextPage]);

  if (!years) return null;

  return (
    <ul className="diary-date-tree" aria-label={label}>
      {[...years].map(([year, months]) => {
        const yearOpen =
          choices[year] ?? (year === initialYear && !!initialYearOpen);
        return (
          <li key={year}>
            <BranchButton
              label={year}
              expanded={yearOpen}
              onClick={() => setChoices({ ...choices, [year]: !yearOpen })}
            />
            {yearOpen && (
              <ul>
                {[...months].map(([month, days]) => {
                  const monthOpen = choices[month] ?? month === initialMonth;
                  return (
                    <li key={month}>
                      <BranchButton
                        buttonRef={
                          month === initialMonth
                            ? initialMonthButton
                            : undefined
                        }
                        label={month.slice(5)}
                        expanded={monthOpen}
                        onClick={() =>
                          setChoices({ ...choices, [month]: !monthOpen })
                        }
                      />
                      {monthOpen && (
                        <ul>
                          {days.map(({ date, problem }) => (
                            <li key={date} className="diary-date-day">
                              <button
                                type="button"
                                aria-label={date}
                                onClick={() => onOpen(date)}
                              >
                                {date.slice(8)}
                              </button>
                              {problem && <span>{problem}</span>}
                            </li>
                          ))}
                        </ul>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </li>
        );
      })}
    </ul>
  );
}
