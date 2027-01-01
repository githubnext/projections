import { sql } from "drizzle-orm";
import { check, foreignKey, index, integer, pgTable, text, unique } from "drizzle-orm/pg-core";

// PostgreSQL reads a backslash in a plain string literal as ordinary text, so each
// qualifier inside the second literal is part of the string. The last unique, index
// and check names are longer than PostgreSQL's 63 bytes, as is the generated one.
export const members = pgTable(
  "library_members",
  {
    id: integer("id").primaryKey(),
    separator: text("separator"),
    label: text("label"),
    pickupBranch: text("preferred_interlibrary_pickup_branch_identifier").unique(),
    cardNumber: text("card_number"),
  },
  (table) => [
    check("members_label_check", sql`${table.separator} <> '\\' AND ${table.label} <> 'see "library_members"."label"'`),
    index("members_label_idx").on(table.label).where(sql`${table.separator} <> '\\' AND ${table.label} <> 'see "library_members"."label"'`),
    unique("library_members_card_number_must_be_unique_across_every_branch_and_region").on(table.cardNumber),
    index("library_members_label_and_separator_lookup_for_the_review_dashboard").on(table.label, table.separator),
    check("library_members_card_number_is_present_whenever_a_label_has_been_assigned", sql`${table.label} IS NULL OR ${table.cardNumber} IS NOT NULL`),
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
