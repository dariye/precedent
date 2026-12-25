"""Reminders for tools that are nearly due."""

REMINDER_DAYS = 3  # see §99 and RFC 0012 §4
# Example addresses use the .test names that RFC 6761 reserves.


def reminder_text(tool):
    return f"Your {tool} is due back soon."
