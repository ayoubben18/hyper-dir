import { useVirtualizer } from "@tanstack/react-virtual";
import {
  type Key,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  type RefObject,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
} from "react";
import "./virtual-rows.css";

export type VirtualRowsHandle = {
  /** Scrolls as little as needed to bring the row at `index` into view. */
  reveal(index: number): void;
  /** Scrolls the row at `index` to the top of the view. */
  showAtTop(index: number): void;
  /** Reveals the row at `index` and focuses its first button once it is drawn. */
  focus(index: number): void;
};

type VirtualRowsProps = {
  count: number;
  /** A row's height in px until it is measured on screen. */
  estimate: number;
  /** Stable across inserts above the row, so a measured row keeps its height. */
  rowKey: (index: number) => Key;
  row: (index: number) => ReactNode;
  /** The scrolling element's class. */
  className: string;
  /** Called as the list scrolls, with the index of the first row in view. */
  onTop?: (index: number) => void;
  /** The list takes focus when clicked, so Home, End and the page keys scroll it. */
  focusable?: boolean;
  /** A key pressed inside the row at `index`. */
  onRowKeyDown?: (event: KeyboardEvent, index: number) => void;
  ref?: Ref<VirtualRowsHandle>;
};

/** A scrolling list that renders only the rows in view (the one user of @tanstack/react-virtual). */
export function VirtualRows({
  count,
  estimate,
  rowKey,
  row,
  className,
  onTop,
  focusable,
  onRowKeyDown,
  ref,
}: VirtualRowsProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const focusing = useRef<number | null>(null);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => estimate,
    getItemKey: rowKey,
    overscan: 8,
    // React 19 warns on flushSync during render; a frame of lag while scrolling is invisible.
    useFlushSync: false,
  });
  useImperativeHandle(
    ref,
    () => ({
      // A row already in full view stays put; any other is centred, so it never lands on
      // an edge half cut off (rows below the view are only estimated until drawn).
      reveal: (index) => {
        const row = virtualizer.measurementsCache[index];
        const view = scroller.current;
        const shown =
          row &&
          view &&
          row.start >= view.scrollTop &&
          row.end <= view.scrollTop + view.clientHeight;
        if (!shown) virtualizer.scrollToIndex(index, { align: "center" });
      },
      showAtTop: (index) => virtualizer.scrollToIndex(index, { align: "start" }),
      focus: (index) => {
        focusing.current = index;
        virtualizer.scrollToIndex(index, { align: "auto" });
        focusDrawn(scroller.current, focusing);
      },
    }),
    [virtualizer],
  );
  // A row far from the view is drawn only after the scroll lands.
  useLayoutEffect(() => focusDrawn(scroller.current, focusing));
  const onScroll =
    onTop &&
    (() =>
      onTop(virtualizer.getVirtualItemForOffset(scroller.current?.scrollTop ?? 0)?.index ?? 0));

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from the rows' own buttons
    <div
      ref={scroller}
      className={className}
      tabIndex={focusable ? 0 : undefined}
      onScroll={onScroll}
      onKeyDown={
        onRowKeyDown &&
        ((event) => {
          const row = (event.target as Element).closest<HTMLElement>(".vrow");
          if (row) onRowKeyDown(event, Number(row.dataset.index));
        })
      }
    >
      <div className="vrows" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((item) => (
          <div
            key={item.key}
            ref={virtualizer.measureElement}
            data-index={item.index}
            className="vrow"
            style={{ transform: `translateY(${item.start}px)` }}
          >
            {row(item.index)}
          </div>
        ))}
      </div>
    </div>
  );
}

/** Focuses the first button of the row `focusing` names, once that row is drawn. */
function focusDrawn(scroller: HTMLElement | null, focusing: RefObject<number | null>) {
  if (focusing.current === null) return;
  const row = scroller?.querySelector(`[data-index="${focusing.current}"]`);
  const button = row?.querySelector("button");
  if (!button) return;
  focusing.current = null;
  button.focus({ preventScroll: true });
}
