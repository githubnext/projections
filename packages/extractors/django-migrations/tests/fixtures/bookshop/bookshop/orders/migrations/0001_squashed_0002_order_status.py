import django.db.models.deletion
from django.conf import settings
from django.db import migrations, models


class Migration(migrations.Migration):

    replaces = [("shoporders", "0001_initial"), ("shoporders", "0002_order_status")]

    initial = True

    dependencies = [
        migrations.swappable_dependency(settings.AUTH_USER_MODEL),
    ]

    operations = [
        migrations.CreateModel(
            name="Order",
            fields=[
                ("id", models.BigAutoField(auto_created=True, primary_key=True, serialize=False, verbose_name="ID")),
                (
                    "customer",
                    models.ForeignKey(on_delete=django.db.models.deletion.PROTECT, to=settings.AUTH_USER_MODEL),
                ),
                (
                    "status",
                    models.CharField(
                        choices=[("new", "New"), ("paid", "Paid")], db_index=True, default="new", max_length=8
                    ),
                ),
                ("placed_at", models.DateTimeField(default=django.utils.timezone.now)),
            ],
        ),
    ]
