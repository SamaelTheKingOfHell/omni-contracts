"""Exact reference values for the GPU release rule: floor(R * (1 - (1 - 1/D)^U)) with 80-digit decimal arithmetic.

Writes reference_vectors.rs.in (an array of (available, d, units, exact_floor)) for the math tests. Inputs span the
real reserve (up to 325,000,000 OMNI = 3.25e14 base units), the rate bounds and the per-batch unit cap (D / 100).
Run: python reference_vectors.py
"""
from decimal import Decimal, getcontext, ROUND_FLOOR
from pathlib import Path

getcontext().prec = 80
reserves = [1, 999, 1_000_000, 123_456_789_012, 10**12, 3_250_000_000_000 // 7, 100_000_000_000_000, 325_000_000_000_000]
rates = [2, 3, 1_000, 25_000_000, 99_999_999, 100_000_000, 123_456_789, 400_000_000]
rows = []
for r in reserves:
    for d in rates:
        for u in sorted({0, 1, 2, 7, 64, 1_000, max(1, d // 100), max(1, d // 1000), 999_983}):
            if d >= 25_000_000 and u > d // 100:
                continue  # beyond the per-batch cap the program never computes
            if d < 25_000_000 and u > 64:
                continue  # tiny D only exercises the math edge, not real batches
            exact = Decimal(r) * (Decimal(1) - (Decimal(1) - Decimal(1) / Decimal(d)) ** u)
            rows.append((r, d, u, int(exact.to_integral_value(rounding=ROUND_FLOOR))))
body = "[\n" + "".join(f"    ({r}, {d}, {u}, {e}),\n" for r, d, u, e in rows) + "]\n"
Path(__file__).with_name("reference_vectors.rs.in").write_text(body, encoding="utf-8")
print(len(rows), "vectors")
