import django.db.models.deletion
from django.db import migrations, models
from vision.fields import uuid_id as _uuid_id


def _unused() -> models.UUIDField:
    """The key every model shares."""
    return models.UUIDField(editable=False, primary_key=True, serialize=False)


def _scanner() -> models.ForeignKey:
    return models.ForeignKey(
        db_index=False, on_delete=django.db.models.deletion.CASCADE, related_name="+", to="vision.scanner"
    )


class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(name="Scanner", fields=[("id", _uuid_id(db_column="uuid"))]),
        migrations.CreateModel(
            name="FeedGroup",
            fields=[
                ("id", _uuid_id()),
                ("scanner", _scanner()),
            ],
        ),
    ]
