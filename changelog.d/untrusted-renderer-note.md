---
section: fixes
---

- **An untrusted custom renderer's note says it needs trust, wherever the document is drawn** (#NEW). Drawing a saved document outside its repository, as the pull request workflow does, a custom renderer's note was git's failure ("isn't in this repository … not a git repository") rather than the reason it draws with the built-in renderer: it's repository code, and nothing granted trust. The trust check now comes first.
