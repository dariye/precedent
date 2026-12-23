from src.loans import LOAN_DAYS, due_in_days


def test_loan_length():
    assert LOAN_DAYS == 14  # §99


def test_due_in_days():
    assert due_in_days(4) == 10
