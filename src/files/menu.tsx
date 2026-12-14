import { type KeyboardEvent, type ReactNode, useEffect, useRef } from "react";
import { Icon, type IconName } from "../shell/icons";

type MenuButtonProps = {
  label: string;
  icon: IconName;
  /** A shortcut hint shown on the button. */
  keys?: string;
  /** A count after the label. */
  count?: number;
  title?: string;
  /** Which edge of the button the menu lines up with. */
  align: "start" | "end";
  open: boolean;
  onOpen: (open: boolean) => void;
  /** The menu's items: `menuitem` or `menuitemradio` buttons, and headings. */
  children: ReactNode;
};

/**
 * A button with its menu below it. The menu takes focus (the checked item, else the first),
 * steps with ↑ ↓ Home End, and closes on Escape (focus back on the button), Tab, a pick or a
 * press outside.
 */
export function MenuButton(props: MenuButtonProps) {
  const { label, icon, keys, count, title, align, open, onOpen, children } = props;
  const at = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const latestOnOpen = useRef(onOpen);
  latestOnOpen.current = onOpen;

  useEffect(() => {
    if (!open) return;
    const first =
      menu.current?.querySelector<HTMLElement>('[aria-checked="true"]') ?? items(menu.current)[0];
    first?.focus();
    const onPress = (event: PointerEvent) => {
      if (!at.current?.contains(event.target as Node)) latestOnOpen.current(false);
    };
    document.addEventListener("pointerdown", onPress);
    return () => document.removeEventListener("pointerdown", onPress);
  }, [open]);

  const onKeyDown = (event: KeyboardEvent) => {
    const all = items(menu.current);
    const index = all.indexOf(document.activeElement as HTMLElement);
    const to = (i: number) => all[(i + all.length) % all.length]?.focus();
    if (event.key === "ArrowDown") to(index + 1);
    else if (event.key === "ArrowUp") to(index - 1);
    else if (event.key === "Home") to(0);
    else if (event.key === "End") to(-1);
    else if (event.key === "Escape") {
      onOpen(false);
      button.current?.focus();
    } else {
      if (event.key === "Tab") onOpen(false);
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div className="fp-menu-at" ref={at}>
      <button
        ref={button}
        type="button"
        className="btn ghost sm"
        aria-haspopup="menu"
        aria-expanded={open}
        title={title}
        onClick={() => onOpen(!open)}
      >
        <Icon name={icon} />
        {label}
        {count !== undefined && <span className="fp-count">{count}</span>}
        {keys && <kbd>{keys}</kbd>}
      </button>
      {open && (
        <div
          ref={menu}
          className="fp-menu"
          role="menu"
          aria-label={label}
          data-align={align}
          onKeyDown={onKeyDown}
          onClick={(event) => {
            if ((event.target as Element).closest("[role^='menuitem']")) onOpen(false);
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}

function items(menu: HTMLElement | null): HTMLElement[] {
  return [...(menu?.querySelectorAll<HTMLElement>("[role^='menuitem']") ?? [])];
}
