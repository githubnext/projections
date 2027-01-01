```text
Examples:
  projections compare main...HEAD -p service-map             what this branch changed
  projections compare HEAD -p service-map                    uncommitted changes
  projections compare main..v2 --all --json
  projections compare HEAD~1.. -p service-map --png change.png --progress 0.5
  projections compare main...HEAD -p service-map --html change.html   one file to open or share
  projections compare main...HEAD -p service-map --apng change.png   the change, animated, as one looping PNG
```
