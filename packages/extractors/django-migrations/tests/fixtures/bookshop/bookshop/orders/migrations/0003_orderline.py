import bookshop.fields
import django.db.models.deletion
from django.db import migrations, models


class Migration(migrations.Migration):

    dependencies = [
        ("catalog", "0003_rename_author_writer"),
        ("shoporders", "0002_order_status"),
    ]

    operations = [
        migrations.CreateModel(
            name="OrderLine",
            fields=[
                ("id", models.BigAutoField(auto_created=True, primary_key=True, serialize=False, verbose_name="ID")),
                ("quantity", models.PositiveIntegerField(default=1)),
                ("total", bookshop.fields.MoneyField()),
                (
                    "book",
                    models.ForeignKey(on_delete=django.db.models.deletion.PROTECT, to="catalog.book"),
                ),
                (
                    "order",
                    models.ForeignKey(
                        on_delete=django.db.models.deletion.CASCADE, related_name="lines", to="shoporders.order"
                    ),
                ),
            ],
        ),
        migrations.SeparateDatabaseAndState(
            database_operations=[
                migrations.RunSQL(
                    "ALTER TABLE shoporders_orderline RENAME TO order_lines",
                    "ALTER TABLE order_lines RENAME TO shoporders_orderline",
                ),
            ],
            state_operations=[
                migrations.AlterModelTable(name="orderline", table="order_lines"),
            ],
        ),
        migrations.RunSQL("CREATE INDEX order_lines_total ON order_lines (total)"),
    ]
