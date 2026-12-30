import { sql } from "drizzle-orm";
import { check, foreignKey, index, integer, pgTable, text } from "drizzle-orm/pg-core";

// PostgreSQL reads a backslash in a plain string literal as ordinary text, so each
// qualifier inside the second literal is part of the string.
export const members = pgTable(
  "library_members",
  {
    id: integer("id").primaryKey(),
    separator: text("separator"),
    label: text("label"),
  },
  (table) => [
    check("members_label_check", sql`${table.separator} <> '\\' AND ${table.label} <> 'see "library_members"."label"'`),
    index("members_label_idx").on(table.label).where(sql`${table.separator} <> '\\' AND ${table.label} <> 'see "library_members"."label"'`),
  ],
);

// Each foreign key name is longer than PostgreSQL's 63-byte limit, and the first two
// generated ones share their first 63 characters.
export const requests = pgTable(
  "interlibrary_loan_requests_awaiting_review",
  {
    id: integer("id").primaryKey(),
    reviewerMemberIdFirst: integer("reviewing_librarian_member_id_first").references(() => members.id),
    reviewerMemberIdSecond: integer("reviewing_librarian_member_id_second").references(() => members.id),
    requesterMemberId: integer("requester_member_id"),
  },
  (table) => [
    foreignKey({
      name: "interlibrary_loan_requests_awaiting_review_requester_member_reference",
      columns: [table.requesterMemberId],
      foreignColumns: [members.id],
    }),
  ],
);
