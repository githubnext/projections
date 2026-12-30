CREATE TABLE "library_members" (
	"id" integer PRIMARY KEY,
	"separator" text,
	"label" text,
	CONSTRAINT "members_label_check" CHECK ("separator" <> '\' AND "label" <> 'see "library_members"."label"')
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
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_ffSr10WxAuzh_fkey" FOREIGN KEY ("reviewing_librarian_member_id_first") REFERENCES "library_members"("id");--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_JJqmPykM3U0n_fkey" FOREIGN KEY ("reviewing_librarian_member_id_second") REFERENCES "library_members"("id");--> statement-breakpoint
ALTER TABLE "interlibrary_loan_requests_awaiting_review" ADD CONSTRAINT "interlibrary_loan_requests_awaiting_review_requester_member_reference" FOREIGN KEY ("requester_member_id") REFERENCES "library_members"("id");