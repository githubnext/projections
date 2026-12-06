from django.db import migrations, models


class Migration(migrations.Migration):

    dependencies = [
        ("shoporders", "0001_initial"),
    ]

    operations = [
        migrations.RemoveField(model_name="order", name="legacy_reference"),
        migrations.AddField(
            model_name="order",
            name="status",
            field=models.CharField(
                choices=[("new", "New"), ("paid", "Paid")], db_index=True, default="new", max_length=8
            ),
        ),
    ]
