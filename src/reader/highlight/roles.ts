/** The syntax roles a Token can take; each is styled by `var(--syn-<role>)`. */
export const ROLES = [
  "plain",
  "keyword",
  "string",
  "comment",
  "constant",
  "function",
  "parameter",
  "punctuation",
  "link",
] as const;

export type Role = (typeof ROLES)[number];

export type Token = { text: string; role: Role };

// TextMate scopes per role. A more specific scope wins, so `punctuation.definition.string`
// stays a string and `keyword.operator` is punctuation.
const SCOPES: Record<Exclude<Role, "plain">, string[]> = {
  keyword: [
    "keyword",
    "storage",
    "keyword.operator.new",
    "keyword.operator.expression",
    "keyword.operator.logical.python",
    "entity.name.tag",
    "markup.heading",
    "entity.name.section",
  ],
  string: [
    "string",
    "string.regexp",
    "punctuation.definition.string",
    "markup.inline.raw",
    "markup.raw",
  ],
  comment: ["comment", "punctuation.definition.comment", "string.comment"],
  constant: [
    "constant",
    "support.constant",
    "variable.language",
    "variable.other.constant",
    "variable.other.enummember",
    "entity.name.type",
    "entity.name.class",
    "entity.name.namespace",
    "entity.other.inherited-class",
    "support.type",
    "support.class",
  ],
  function: [
    "entity.name.function",
    "support.function",
    "variable.function",
    "meta.function-call.generic",
  ],
  parameter: [
    "variable.parameter",
    "entity.other.attribute-name",
    "meta.object-literal.key",
    "support.type.property-name",
  ],
  punctuation: ["punctuation", "keyword.operator", "meta.brace"],
  link: ["markup.underline.link", "string.other.link", "constant.other.reference.link"],
};

// A role travels through Shiki as a token colour: role i is the colour #00000i.
const colourOf = (role: Role) => `#${ROLES.indexOf(role).toString(16).padStart(6, "0")}`;

export function roleOf(colour: string | undefined): Role {
  return ROLES[Number.parseInt(colour?.slice(1) ?? "", 16)] ?? "plain";
}

/** A Shiki theme whose colours name roles, not colours. */
export const ROLE_THEME = {
  name: "hyper-dir-roles",
  type: "dark" as const,
  fg: colourOf("plain"),
  bg: colourOf("plain"),
  settings: [
    { settings: { foreground: colourOf("plain") } },
    ...Object.entries(SCOPES).map(([role, scope]) => ({
      scope,
      settings: { foreground: colourOf(role as Role) },
    })),
  ],
};
