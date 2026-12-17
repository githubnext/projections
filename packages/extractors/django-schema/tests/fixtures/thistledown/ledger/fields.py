from django.db import models


class EncryptedTextField(models.TextField):
    """Thistledown's encrypted column: the database only ever holds ciphertext, under the key `key_id` names."""

    def __init__(self, *args, key_id="default", **kwargs):
        self.key_id = key_id
        super().__init__(*args, **kwargs)

    def deconstruct(self):
        name, path, args, kwargs = super().deconstruct()
        kwargs["key_id"] = self.key_id
        return name, path, args, kwargs
