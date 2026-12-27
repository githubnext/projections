from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [('people', '0001_initial')]
    operations = [
        migrations.AlterField('person', 'handle', models.CharField(max_length=40, unique=True, db_index=True)),
        migrations.AddField('team', 'members', models.ManyToManyField(to=settings.AUTH_USER_MODEL)),
        migrations.CreateModel(name='Self', fields=[('id', models.BigAutoField(primary_key=True)), ('links', models.ManyToManyField('self'))]),
        migrations.AddField('team', 'id', models.IntegerField(null=True)),
    ]
