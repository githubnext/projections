from django.db import migrations

from regions.operations import build_operations


class Migration(migrations.Migration):
    dependencies = [('regions', '0001_initial'), helper()]
    operations = build_operations() + [migrations.RunPython(migrations.RunPython.noop)]
