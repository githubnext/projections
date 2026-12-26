from django.db import migrations, models

class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(name='Region', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),
        migrations.CreateModel(name='Site', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),
        migrations.CreateModel(name='Rack', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),
    ]
