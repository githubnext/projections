CREATE TABLE "library_members" (
	"id" integer PRIMARY KEY NOT NULL,
	"separator" text,
	"label" text,
	CONSTRAINT "members_label_check" CHECK ("library_members"."separator" <> '\' AND "library_members"."label" <> 'see "library_members"."label"')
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
CREATE INDEX "members_label_idx" ON "library_members" USING btree ("label") WHERE "library_members"."separator" <> '\' AND "library_members"."label" <> 'see "library_members"."label"';