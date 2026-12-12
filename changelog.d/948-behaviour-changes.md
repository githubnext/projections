---
section: behaviour-changes
---

- **`terraform-modules` numbers every nested block, lone or not** (#948). A nested block that was the only one of its type now gains an index in its value keys: `route.gateway_id` is now `route[0].gateway_id` and `dynamic.route.content.nat_gateway_id` is `dynamic.route[0].content[0].nat_gateway_id`. Blocks that already repeated keep their keys. Re-extract both sides of a comparison with this version; comparing against an extraction from an earlier version shows the arguments of those previously unindexed blocks as removed and re-added.
