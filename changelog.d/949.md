---
section: fixes
---

- **A projection's verification no longer collides with another's extraction, or overflows the artifact's path limit** (#PR). The Action wrote a verification at `projections/<id>.verification.json`, which is also where it wrote the extraction of a projection whose ID ends in `.verification` (one replaced the other, and the hosted view rejected the artifact), and which no reader accepted for an ID of more than 87 characters. Each kind of document now has its own directory, and the Action refuses to write two documents at one path.
