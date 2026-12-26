from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [('regions', '0002_generated')]
    operations = [migrations.AddField('rack', 'label', models.CharField(max_length=20))]
