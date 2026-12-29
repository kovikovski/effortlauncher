import { useLayoutEffect, useRef, type ReactNode } from "react";
import { PAGES, type Page } from "./Rail";

interface Props {
  page: Page;
  animate: boolean;
  render: (page: Page) => ReactNode;
}

// При смене раздела прежний слой сразу освобождается, включая списки и подписки.
// key даёт один переход на вход, без второго дерева и таймера размонтирования.
export function PageStack({ page, animate, render }: Props) {
  const previous = useRef(page);
  const direction = PAGES.indexOf(page) >= PAGES.indexOf(previous.current) ? "down" : "up";
  useLayoutEffect(() => {
    previous.current = page;
  }, [page]);
  return (
    <div className="page-stack">
      <Layer key={page} direction={direction} animate={animate}>
        {render(page)}
      </Layer>
    </div>
  );
}
function Layer({
  direction,
  animate,
  children,
}: {
  direction: string;
  animate: boolean;
  children: ReactNode;
}) {
  const initial = useRef(direction);
  return (
    <div className={`page-layer ${animate ? "in" : "idle"} ${initial.current}`}>{children}</div>
  );
}
