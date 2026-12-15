---
name: calculator
description: Compute sums and differences of integers with the calculator MCP server tools. Use it when a calculation involves adding or subtracting whole numbers.
---

# Calculator

The calculator MCP server computes with two tools, each taking two integers `a` and `b`:

| Tool  | Result    | Returned as        |
|-------|-----------|--------------------|
| `sum` | `a + b`   | text               |
| `sub` | `a - b`   | structured integer |

## How to use it

- Call one tool per operation. For an expression with several operations, chain the calls
  and feed each result into the next one, following the usual precedence.
- `a` and `b` are 32 bits signed integers. The result is a 64 bits signed integer, so it can
  exceed the range of the inputs: split a computation whose intermediate value would not fit
  an input.
- Decimal numbers are not supported. Say so instead of rounding the operands silently.

See [examples.md](examples.md) for worked calls.
