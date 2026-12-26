from django.db import migrations, models
import swapper


class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(
            name='Person',
            fields=[
                ('id', models.AutoField(primary_key=True)),
                ('handle', models.CharField(max_length=30, unique=True)),
            ],
            options={'swappable': 'AUTH_USER_MODEL'},
        ),
        migrations.CreateModel(
            name='Team',
            fields=[
                ('pk1', models.IntegerField()),
                ('pk2', models.IntegerField()),
                ('pk', models.CompositePrimaryKey('pk1', 'pk2')),
                ('lead', models.ForeignKey(on_delete=models.CASCADE, to=swapper.get_model_name('people', 'Lead'))),
            ],
        ),
    ]
