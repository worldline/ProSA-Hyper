# Calculator examples

## `12 + 30`

```json
{ "name": "sum", "arguments": { "a": 12, "b": 30 } }
```

Returns the text `42`.

## `7 - 10`

```json
{ "name": "sub", "arguments": { "a": 7, "b": 10 } }
```

Returns the structured content `-3`.

## `(5 + 3) - 2`

1. `sum` with `a = 5`, `b = 3` returns `8`.
2. `sub` with `a = 8`, `b = 2` returns `6`.
