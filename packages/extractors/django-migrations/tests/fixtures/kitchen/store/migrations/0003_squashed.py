from django.db import migrations, models


class Migration(migrations.Migration):
    replaces = [('shop', '0003_a'), ('shop', '0004_b'), 'bad']
    dependencies = [('shop', '0002_changes'), ('shop', '0009_missing'), ('people', '__latest__'), ("nope", "0001")]
    operations = [
        migrations.AddField('code', 'squashed', models.SmallIntegerField(default=+1)),
        migrations.AddField(model_name='code', name='seq', field=models.SmallAutoField(primary_key=False, serialize=False)),
    ]
