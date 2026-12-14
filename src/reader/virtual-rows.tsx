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
import { useCaret } from "./caret";
import { useTopInset } from "./top-inset";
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
  /** Room in px left clear above the first row; a revealed row lands below it. */
  inset?: number;
  /** The scrolling element's class. */
  className: string;
  /** Called as the list scrolls, with the index of the first row in view. */
  onTop?: (index: number) => void;
  /** The list is read-only text with a caret (see `caret.ts`): it takes focus when clicked. */
  caret?: boolean;
  /**
   * A key pressed inside the row at `index`, or on the list itself (`index` is then the row
   * last clicked or focused). Set, a clicked row also takes focus: WebKit leaves it unfocused.
   */
  onRowKeyDown?: (event: KeyboardEvent, index: number) => void;
  ref?: Ref<VirtualRowsHandle>;
};

/** A scrolling list that renders only the rows in view (the one user of @tanstack/react-virtual). */
export function VirtualRows({
  count,
  estimate,
  rowKey,
  row,
  inset = 0,
  className,
  onTop,
  caret,
  onRowKeyDown,
  ref,
}: VirtualRowsProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const focusing = useRef<number | null>(null);
  // The row keys on the list itself step from.
  const active = useRef<number | null>(null);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => estimate,
    getItemKey: rowKey,
    paddingStart: inset,
    scrollPaddingStart: inset,
    overscan: 8,
    // React 19 warns on flushSync during render; a frame of lag while scrolling is invisible.
    useFlushSync: false,
  });
  useImperativeHandle(
    ref,
    () => ({
      // A row already in full view stays put; any other is centred, so it never lands on an
      // edge half cut off. Only a drawn row's box counts: rows not drawn are only estimated,
      // and wrapped rows run taller than the estimate. Once the scroll settles on measured
      // heights it is checked again.
      reveal: (index) => {
        const reveal = (tries: number) => {
          if (drawnInView(scroller.current, index, inset)) return;
          virtualizer.scrollToIndex(index, {
            align: "center",
            onSettled: () => tries > 0 && reveal(tries - 1),
          });
        };
        reveal(2);
      },
      showAtTop: (index) => virtualizer.scrollToIndex(index, { align: "start" }),
      focus: (index) => {
        focusing.current = index;
        active.current = index;
        virtualizer.scrollToIndex(index, { align: "auto" });
        focusDrawn(scroller.current, focusing);
      },
    }),
    [virtualizer, inset],
  );
  useTopInset(scroller, inset);
  const caretView = useCaret(scroller, caret);
  // A row far from the view is drawn only after the scroll lands.
  useLayoutEffect(() => focusDrawn(scroller.current, focusing));
  const onScroll =
    onTop &&
    (() =>
      onTop(virtualizer.getVirtualItemForOffset(scroller.current?.scrollTop ?? 0)?.index ?? 0));

  const rowOf = (target: EventTarget) => (target as Element).closest<HTMLElement>(".vrow");
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from the rows' own buttons
    <div
      ref={scroller}
      className={className}
      {...caretView.props}
      tabIndex={caret ? 0 : onRowKeyDown ? -1 : undefined}
      onScroll={onScroll}
      onClick={
        onRowKeyDown &&
        ((event) => {
          const row = rowOf(event.target);
          if (!row) return;
          active.current = Number(row.dataset.index);
          // On click, not pointer down: WebKit's own mousedown handling would blur it again.
          const button = (event.target as Element).closest("button");
          if (button && document.activeElement !== button) button.focus({ preventScroll: true });
        })
      }
      onFocus={
        onRowKeyDown &&
        ((event) => {
          const row = rowOf(event.target);
          if (row) active.current = Number(row.dataset.index);
        })
      }
      onKeyDown={
        onRowKeyDown &&
        ((event) => {
          const row = rowOf(event.target);
          const index = row ? Number(row.dataset.index) : active.current;
          if (index !== null && index < count) onRowKeyDown(event, index);
        })
      }
    >
      <div key={caretView.drawn} className="vrows" style={{ height: virtualizer.getTotalSize() }}>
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

/** Whether the row at `index` is drawn and wholly inside the scroller's view, below `inset`. */
function drawnInView(scroller: HTMLElement | null, index: number, inset: number): boolean {
  const row = scroller?.querySelector(`[data-index="${index}"]`);
  if (!scroller || !row) return false;
  const at = row.getBoundingClientRect();
  const view = scroller.getBoundingClientRect();
  return at.height > 0 && at.top >= view.top + inset && at.bottom <= view.bottom;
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
