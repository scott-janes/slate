// The `NBD:` a suggestion ("nit") starts with, in the comment box, as
// slate-core reads it there (`code_review/page.rs`). A saved comment says
// itself whether it is one (`CodeComment.nit`).
const NBD = /^\s*nbd:[^\S\n]*/i;

/** What the box's Nit button puts first. */
export const NIT = "NBD: ";

/** The mark `draft` starts with; empty: it isn't a nit. */
export const nitMark = (draft: string): string => NBD.exec(draft)?.[0] ?? "";

/** Whether `draft` says nothing, its mark aside. */
export const isBlank = (draft: string): boolean => !draft.slice(nitMark(draft).length).trim();
