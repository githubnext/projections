from django.db import migrations, models
import swapper


class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(
            name='Page',
            fields=[('id', models.AutoField(primary_key=True))],
            options={'swappable': swapper.swappable_setting('pages', 'Page')},
        ),
    ]
