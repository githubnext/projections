from django.db import migrations, models

class Migration(migrations.Migration):
    initial = True
    dependencies = [('inventory', '0001_initial')]
    operations = [
        migrations.CreateModel(name='Product', fields=[
            ('id', models.AutoField(primary_key=True)),
            ('stock', models.ManyToManyField(to='inventory.product')),
        ]),
    ]
