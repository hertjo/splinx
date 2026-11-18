"""Examples for the spell.* commands."""

FIXTURES = {
    "spell-labels": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("title", "text.create", {"x": 30, "y": 70, "text": "Temprature of the the sample", "size": 16}),
        ("axis", "text.create", {"x": 30, "y": 130, "text": "Responce time (s)", "size": 16}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"spell-labels": "two labels with misspelt words (\"Temprature\", \"Responce\") and a repeated \"the\""}

EXAMPLES = {
    "spell.check": {"title": "Find the misspelt and repeated words", "fixture": "spell-labels", "picture": False, "calls": [
        ("spell.check", {"suggestions": 3})]},
    "spell.suggest": {"title": "Suggestions for one word", "picture": False, "calls": [
        ("spell.suggest", {"word": "recieve", "limit": 4})]},
    "spell.change": {"title": "Correct one word", "fixture": "spell-labels", "calls": [
        ("spell.change", {"id": "$axis", "start": 0, "end": 8, "to": "Response", "word": "Responce"})]},
    "spell.changeAll": {"title": "Correct a word everywhere", "fixture": "spell-labels", "calls": [
        ("spell.changeAll", {"word": "Temprature", "to": "Temperature"})]},
    "spell.ignore": {"title": "Accept a word for this session", "picture": False, "calls": [
        ("spell.ignore", {"word": "Splinx"})]},
    "spell.dictionary": {"title": "Add words to the custom dictionary", "picture": False, "calls": [
        ("spell.dictionary", {"add": ["Splinx", "photoactivation"]})]},
    "spell.languages": {"title": "The dictionaries available", "picture": False, "calls": [("spell.languages", {})]},
    "spell.setLanguage": {"title": "Check in English (USA)", "picture": False, "calls": [
        ("spell.setLanguage", {"language": "en_US"})]},
    "spell.loadDictionary": {"title": "Read a Hunspell dictionary from files", "picture": False, "calls": [
        ("spell.loadDictionary", {"affData": "SET UTF-8\nTRY aeiou\nSFX S Y 1\nSFX S 0 s .\n",
                                  "dicData": "3\nphoton/S\nphonon/S\nexciton/S\n", "code": "physics",
                                  "name": "Physics terms", "use": False}),
        ("spell.check", {"text": "Photons and phonon sound", "language": "physics", "suggestions": 0})]},
    "spell.auto": {"title": "Underline misspelt words while typing", "picture": False, "calls": [
        ("spell.auto", {"on": True})]},
}
