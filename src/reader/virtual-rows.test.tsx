// @vitest-environment happy-dom
import { cleanup, render } from "@testing-library/react";
import { createRef } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { VirtualRows, type VirtualRowsHandle } from "./virtual-rows";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("reveal scrolls to a row the estimate places in view but whose wrapped rows push it out", () => {
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(600);
  const list = createRef<VirtualRowsHandle>();
  const { container } = render(
    <VirtualRows
      ref={list}
      className="code"
      count={30}
      estimate={20}
      rowKey={(index) => index}
      row={(index) => <span>line {index}</span>}
    />,
  );
  const scroller = container.querySelector(".code") as HTMLElement;
  const scrolled = vi.spyOn(scroller, "scrollTo");
  // Drawn, the rows wrap to 60px each, three times the 20px estimate, in a 600px view.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const index = (this as HTMLElement).dataset.index;
    const box = index === undefined ? { y: 0, height: 600 } : { y: Number(index) * 60, height: 60 };
    return DOMRect.fromRect({ x: 0, width: 300, ...box });
  });

  list.current?.reveal(8);
  expect(scrolled).not.toHaveBeenCalled();

  list.current?.reveal(15);
  expect(scrolled).toHaveBeenCalled();
});
