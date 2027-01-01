---
section: fixes
---

- **A `terraform-modules` script can no longer take an ID the built-in gives a declaration** (#2062). `add` refuses, as an item's ID or in its `previousIds`, any address the built-in could draw in this revision or another: one in the root module (`aws_instance.web`), a module's (`module:network`), and one in a module directory, prefixed with that directory (`network:aws_vpc.main`, `app:blue:aws_instance.web`). A script could otherwise remove a declaration and add it back with other data, or claim another revision's as a previous ID, and a comparison would show a declaration that was removed as modified instead. A previous ID that names an item the extraction has now, such as a relationship, is refused too.
