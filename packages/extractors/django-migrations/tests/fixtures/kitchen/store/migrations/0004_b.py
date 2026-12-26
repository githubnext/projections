from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [('shop', '0003_a')]
    operations = [migrations.AddField('code', 'never2', models.TextField())]
