import { useVirtualizer } from "@tanstack/react-virtual";
import { type Key, type ReactNode, type Ref, useImperativeHandle, useRef } from "react";
import "./virtual-rows.css";

export type VirtualRowsHandle = {
  /** Scrolls as little as needed to bring the row at `index` into view. */
  reveal(index: number): void;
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
  ref?: Ref<VirtualRowsHandle>;
};

/** A scrolling list that renders only the rows in view (the one user of @tanstack/react-virtual). */
export function VirtualRows({ count, estimate, rowKey, row, className, ref }: VirtualRowsProps) {
  const scroller = useRef<HTMLDivElement>(null);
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
    () => ({ reveal: (index) => virtualizer.scrollToIndex(index, { align: "auto" }) }),
    [virtualizer],
  );

  return (
    <div ref={scroller} className={className}>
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
