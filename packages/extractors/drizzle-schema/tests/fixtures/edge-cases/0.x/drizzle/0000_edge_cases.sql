CREATE TABLE "library_members" (
	"id" integer PRIMARY KEY NOT NULL,
	"separator" text,
	"label" text,
	"preferred_interlibrary_pickup_branch_identifier" text,
	"card_number" text,
	CONSTRAINT "library_members_preferred_interlibrary_pickup_branch_identifier_unique" UNIQUE("preferred_interlibrary_pickup_branch_identifier"),
	CONSTRAINT "library_members_card_number_must_be_unique_across_every_branch_and_region" UNIQUE("card_number"),
	CONSTRAINT "members_label_check" CHECK ("library_members"."separator" <> '\' AND "library_members"."label" <> 'see "library_members"."label"'),
	CONSTRAINT "library_members_card_number_is_present_whenever_a_label_has_been_assigned" CHECK ("library_members"."label" IS NULL OR "library_members"."card_number" IS NOT NULL)
);
--> statement-breakpoint
CREATE TABLE "interlibrary_loan_requests_awaiting_review" (
	"id" integer PRIMARY KEY NOT NULL,
	"reviewing_librarian_member_id_first" integer,
	"reviewing_librarian_member_id_second" integer,
	"requester_member_id" integer
);
--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_reviewing_librarian_member_id_first_library_members_id_fk" FOREIGN KEY ("reviewing_librarian_member_id_first") REFERENCES "public"."library_members"("id") ON DELETE no action ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_reviewing_librarian_member_id_second_library_members_id_fk" FOREIGN KEY ("reviewing_librarian_member_id_second") REFERENCES "public"."library_members"("id") ON DELETE no action ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_requester_member_reference" FOREIGN KEY ("requester_member_id") REFERENCES "public"."library_members"("id") ON DELETE no action ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "members_label_idx" ON "library_members" USING btree ("label") WHERE "library_members"."separator" <> '\' AND "library_members"."label" <> 'see "library_members"."label"';--> statement-breakpoint
CREATE INDEX "library_members_label_and_separator_lookup_for_the_review_dashboard" ON "library_members" USING btree ("label","separator");