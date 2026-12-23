"""Loans for the tool library."""

LOAN_DAYS = 14  # §99


def due_in_days(days_out):
    return LOAN_DAYS - days_out
