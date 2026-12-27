from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [('shop', '0002_changes')]
    operations = [migrations.AddField('code', 'never', models.TextField())]
