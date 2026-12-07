from django.db import migrations, models


class Migration(migrations.Migration):

    dependencies = [
        ("catalog", "0002_book_isbn_alter_book_price"),
    ]

    operations = [
        migrations.RenameModel(old_name="Author", new_name="Writer"),
        migrations.RenameField(model_name="book", old_name="title", new_name="name"),
        migrations.AlterModelTable(name="tag", table="catalog_tags"),
        migrations.AlterUniqueTogether(name="book", unique_together={("author", "name")}),
        migrations.AddConstraint(
            model_name="book",
            constraint=models.CheckConstraint(condition=models.Q(("price__gte", 0)), name="price_not_negative"),
        ),
        migrations.RemoveField(model_name="book", name="stock"),
    ]
