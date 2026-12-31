CREATE TABLE "library_members" (
	"id" integer PRIMARY KEY,
	"separator" text,
	"label" text,
	"preferred_interlibrary_pickup_branch_identifier" text UNIQUE,
	"card_number" text CONSTRAINT "library_members_card_number_must_be_unique_across_every_branch_and_region" UNIQUE,
	CONSTRAINT "members_label_check" CHECK ("separator" <> '\' AND "label" <> 'see "library_members"."label"'),
	CONSTRAINT "library_members_card_number_is_present_whenever_a_label_has_been_assigned" CHECK ("label" IS NULL OR "card_number" IS NOT NULL)
);
--> statement-breakpoint
CREATE TABLE "interlibrary_loan_requests_awaiting_review" (
	"id" integer PRIMARY KEY,
	"reviewing_librarian_member_id_first" integer,
	"reviewing_librarian_member_id_second" integer,
	"requester_member_id" integer
);
--> statement-breakpoint
CREATE INDEX "members_label_idx" ON "library_members" ("label") WHERE "separator" <> '\' AND "label" <> 'see "library_members"."label"';--> statement-breakpoint
CREATE INDEX "library_members_label_and_separator_lookup_for_the_review_dashboard" ON "library_members" ("label","separator");--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_ffSr10WxAuzh_fkey" FOREIGN KEY ("reviewing_librarian_member_id_first") REFERENCES "library_members"("id");--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_JJqmPykM3U0n_fkey" FOREIGN KEY ("reviewing_librarian_member_id_second") REFERENCES "library_members"("id");--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_requester_member_reference" FOREIGN KEY ("requester_member_id") REFERENCES "library_members"("id");