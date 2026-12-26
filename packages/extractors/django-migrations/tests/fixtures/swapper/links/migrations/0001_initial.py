from django.db import migrations, models
import django.db.models.deletion
import swapper


class Migration(migrations.Migration):
    initial = True
    dependencies = [swapper.dependency('pages', 'Page')]
    operations = [
        migrations.CreateModel(
            name='Link',
            fields=[
                ('id', models.AutoField(primary_key=True)),
                ('page', models.ForeignKey(on_delete=django.db.models.deletion.CASCADE, to=swapper.get_model_name('pages', 'Page'))),
            ],
        ),
    ]
