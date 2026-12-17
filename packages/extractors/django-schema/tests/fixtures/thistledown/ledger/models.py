from django.db import models

from .fields import EncryptedTextField


class SoftDeleteModel(models.Model):
    """Thistledown's soft delete: a row is never deleted, only stamped, and kept for `retention_days`."""

    retention_days = 30
    deleted_at = models.DateTimeField(null=True, blank=True)

    class Meta:
        abstract = True


class Account(SoftDeleteModel):
    name = models.CharField(max_length=120)
    tax_id = EncryptedTextField(key_id="pii")

    class Meta:
        db_table = "ledger_accounts"


class Invoice(SoftDeleteModel):
    retention_days = 3650
    account = models.ForeignKey(Account, on_delete=models.PROTECT)
    total = models.DecimalField(max_digits=12, decimal_places=2)
    memo = EncryptedTextField(key_id="notes", blank=True)


class AuditEntry(models.Model):
    action = models.CharField(max_length=40)
    invoice = models.ForeignKey(Invoice, null=True, on_delete=models.SET_NULL)

    class Meta:
        db_table = "audit"
