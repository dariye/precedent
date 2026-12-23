"""Reminders for tools that are nearly due."""

REMINDER_DAYS = 3  # RFC 0012 §4 and §99
# Example addresses use the .test names that RFC 6761 reserves.


def reminder_text(tool):
    return f"Your {tool} is due back soon."
