---
section: behaviour-changes
---

- **`terraform-modules` numbers every nested block, lone or not** (#948). Value keys of nested blocks gain an index: `route.gateway_id` is now `route[0].gateway_id` and `dynamic.route.content.nat_gateway_id` is `dynamic.route[0].content[0].nat_gateway_id`. Re-extract both sides of a comparison with this version; comparing against an extraction from an earlier version shows every nested block's arguments as removed and re-added.
