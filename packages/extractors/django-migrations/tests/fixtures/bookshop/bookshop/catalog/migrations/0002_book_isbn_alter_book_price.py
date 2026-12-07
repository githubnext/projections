from django.db import migrations, models


def backfill_isbn(apps, schema_editor):
    Book = apps.get_model("catalog", "Book")
    Book.objects.filter(isbn__isnull=True).update(isbn="")


class Migration(migrations.Migration):

    dependencies = [
        ("catalog", "0001_initial"),
    ]

    operations = [
        migrations.AddField(
            model_name="book",
            name="isbn",
            field=models.CharField(max_length=13, null=True, unique=True),
        ),
        migrations.AlterField(
            model_name="book",
            name="price",
            field=models.DecimalField(decimal_places=2, max_digits=10),
        ),
        migrations.AddField(
            model_name="book",
            name="stock",
            field=models.PositiveIntegerField(default=0),
            preserve_default=False,
        ),
        migrations.AddIndex(
            model_name="book",
            index=models.Index(fields=["-published", "title"], name="catalog_book_recent"),
        ),
        migrations.RunPython(backfill_isbn, migrations.RunPython.noop),
    ]
