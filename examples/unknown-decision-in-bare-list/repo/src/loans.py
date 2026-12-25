"""Loans for the tool library."""

LOAN_DAYS = 14  # see the rules (§1, 9) before changing this
MAX_RENEWALS = 1  # §2


def due_in_days(days_out):
    return LOAN_DAYS - days_out
