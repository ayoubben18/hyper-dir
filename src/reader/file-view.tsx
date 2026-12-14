import type { ReactNode } from "react";
import { type FileContent, file, type Split, type TabFile, useCommand, useResource } from "../core";
import { CodeView } from "./code-view";
import type { Find, SetFind } from "./find";
import { languageOf } from "./highlight";
import { isMarkdown, MarkdownView } from "./markdown";

type FileViewProps = {
  file: TabFile;
  split: Split;
  index: number;
  /** The Split's Find, shown over text only. */
  find: Find | null;
  setFind: SetFind;
};

/** A Split's file, by what it holds: code, rendered Markdown, an image, or a note saying why it isn't shown. */
export function FileView({ file: tabFile, ...rest }: FileViewProps) {
  const read = useResource(file, tabFile);
  if (read.status === "loading") return null;
  if (read.status === "error") {
    const gone = read.error.kind === "folderMissing" || read.error.kind === "notRegistered";
    return <Note text={gone ? "Worktree no longer exists." : `Not read: ${read.error.message}`} />;
  }
  return <Content content={read.data.content} file={tabFile} {...rest} />;
}

function Content({
  content,
  file,
  split,
  index,
  find,
  setFind,
}: FileViewProps & { content: FileContent }) {
  switch (content.kind) {
    case "text":
      return (
        <>
          {content.lossy && <Note text="Not valid UTF-8: some characters are shown as �." />}
          {content.plain && <Note text="Too large to colour, so shown plain." />}
          {isMarkdown(file.path) && split.mode === "rendered" && !content.plain ? (
            <MarkdownView
              text={content.text}
              file={file}
              split={split}
              index={index}
              find={find}
              setFind={setFind}
            />
          ) : (
            <CodeView
              text={content.text}
              language={content.plain ? null : languageOf(file.path)}
              split={split}
              index={index}
              find={find}
              setFind={setFind}
            />
          )}
        </>
      );
    case "image":
      return (
        <div className="image">
          {/* A data: URL only, so an SVG renders as an image and never runs. */}
          <img src={`data:${content.mime};base64,${content.base64}`} alt={file.path} />
        </div>
      );
    case "binary":
      return <Note text={`Binary file, ${sizeText(content.size)}.`} reveal={file} />;
    case "tooLarge":
      return <Note text={`Too large to show, ${sizeText(content.size)}.`} reveal={file} />;
    case "missing":
      return <Note text="Deleted from disk." />;
  }
}

/** Why something isn't shown, with Reveal in Finder for a file on disk, or the actions it is given. */
export function Note({
  text,
  reveal,
  children,
}: {
  text: string;
  reveal?: TabFile;
  children?: ReactNode;
}) {
  const show = useCommand((c) => c.fileReveal);
  return (
    <div className="hint note">
      <p>{text}</p>
      {children}
      {reveal && (
        <button
          type="button"
          className="btn sm"
          onClick={() => void show.run(reveal.worktree, reveal.path)}
        >
          Reveal in Finder
        </button>
      )}
    </div>
  );
}

export function sizeText(bytes: number | null): string {
  const size = bytes ?? 0;
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}
