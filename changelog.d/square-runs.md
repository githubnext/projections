---
section: renderers
---

- **Every arrow is horizontal and vertical runs joined by quarter turns of one radius** (#821). The graph views, dependency injection, GitHub Actions and database links no longer draw an arrow as a diagonal swoop or with a stretched corner. A small sideways shift (less than two turns' worth) is drawn as a brief S: two smooth bends joined by a short slant, never longer than two turns. A turn is smaller than the standard 20 only where it meets the next turn, the arrow's start or its arrowhead's lead-in. An arrow whose last leg is shorter than its lead-in still turns into it instead of meeting it at a sharp corner. Database links and arrows that carry two relationships now pass the `link-shape` advice.
