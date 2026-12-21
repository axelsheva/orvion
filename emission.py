"""Illustrative yearly supply model. Units are illustrative atomic units."""
import argparse
import csv
from fractions import Fraction
import sys

def simulate(initial, annual_burn):
    if initial < 0 or annual_burn < 0:
        raise ValueError("Negative input")
    supply = initial
    for year in range(1, 21):
        rate = max(Fraction(1, 100), Fraction(5, 100) * Fraction(85, 100) ** (year - 1))
        issue = supply * rate.numerator // rate.denominator
        end = supply + issue - annual_burn
        if end < 0:
            raise ValueError("Burn exceeds available supply")
        yield year, supply, f"{float(rate * 100):.8f}", issue, annual_burn, end
        supply = end

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--initial", type=int, default=100_000_000 * 10**6)
    parser.add_argument("--annual-burn", type=int, default=0)
    args = parser.parse_args()
    rows = list(simulate(args.initial, args.annual_burn))
    writer = csv.writer(sys.stdout)
    writer.writerow(["year","start_atomic","rate_percent","issued_atomic","burned_atomic","end_atomic"])
    writer.writerows(rows)
