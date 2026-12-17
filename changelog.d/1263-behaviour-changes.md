---
section: behaviour-changes
---

- **`go-orm-schema` finds an inferred foreign key's table by the names the code gives tables first** (#1263). A `<name>_id` column is linked to the table given that name, or its plural, before one a naming rule or a pass of your own renamed to it: with a `shop_` prefix, `shop_user_id` stays `ShopUser`'s rather than becoming `User`'s, now `shop_users`. An extension that renames tables can link a few columns differently from before. A table or column name beyond ASCII (`köy_id`) no longer makes the extraction fail while pluralizing.
