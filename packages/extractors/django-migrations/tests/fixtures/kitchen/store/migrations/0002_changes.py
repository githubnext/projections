from django.db import migrations, models
from django.db.models import deletion
from ..fields import MoneyField
from .helpers import forwards

OPS = [migrations.AddField('category', 'note', models.TextField(blank=True, default=''))]
EXTRA = OPS + [
    migrations.AlterField(
        model_name='category',
        name='weight',
        field=models.FloatField(default=2.0, null=True),
        preserve_default=False,
    ),
]
LABEL = "x" \
    "y"


class Migration(migrations.Migration):
    dependencies = [('shop', '0001_initial')]
    run_before = [('people', '0002_more')]
    operations = [
        *EXTRA,
        migrations.RenameField('product', 'title', 'name'),
        migrations.RenameModel('Unmanaged', 'Code'),
        migrations.AlterModelTable(name='category', table='categories'),
        migrations.AlterModelTableComment(name='category', table_comment=None),
        migrations.AlterModelOptions(name='code', options={'managed': True, 'verbose_name': LABEL}),
        migrations.AlterUniqueTogether(name='category', unique_together={('parent', 'name')}),
        migrations.AlterIndexTogether(name='category', index_together=set()),
        migrations.AlterOrderWithRespectTo(name='product', order_with_respect_to='category'),
        migrations.RemoveIndex(model_name='product', name='product_sku_idx'),
        migrations.RenameIndex(model_name='product', new_name='product_new_idx', old_name='product_recent_idx'),
        migrations.RenameIndex(model_name='category', new_name='cat_name_idx', old_fields=('name', 'slug')),
        migrations.RemoveConstraint(model_name='product', name='price_positive'),
        migrations.AlterConstraint(model_name='product', name='unique_title_per_category', constraint=models.UniqueConstraint(fields=['category', 'name'], name='unique_title_per_category', deferrable=models.Deferrable.DEFERRED)),
        migrations.AddConstraint('product', models.CheckConstraint(condition=models.Q(price__lte=10 ** 6), name='price_bounded')),
        migrations.AddIndex('category', models.Index(fields=['note'], name='category_note_idx', opclasses=['text_pattern_ops'])),
        migrations.AddField('product', 'money', MoneyField(default=0)),
        migrations.AddField('product', 'lazy', models.CharField(max_length=lambda: 10, default=lambda x, y: x)),
        migrations.AddField('ghost', 'boo', models.TextField()),
        migrations.RemoveField('product', 'legacy'),
        migrations.RunSQL(
            sql="""
                CREATE INDEX CONCURRENTLY product_lower ON shop_product (lower(name));
            """,
            reverse_sql=migrations.RunSQL.noop,
        ),
        migrations.RunSQL(["UPDATE x SET y = 1", ("UPDATE z SET w = %s", [2])]),
        migrations.RunPython(forwards, migrations.RunPython.noop, elidable=True),
        migrations.RunPython(code=lambda apps, editor: None),
        migrations.DeleteModel('ProxyProduct'),
        migrations.CreateModel('Through', [('id', models.AutoField(primary_key=True)), ('a', models.ForeignKey('shop.Code', models.CASCADE, to_field='code')), ('b', models.OneToOneField('people.Person', on_delete=models.CASCADE, primary_key=False))]),
        migrations.AddField('category', 'members', models.ManyToManyField('people.Person', through='shop.Through', through_fields=('a', 'b'))),
        migrations.AddField('category', 'others', models.ManyToManyField(to='elsewhere.Thing')),
        migrations.AddField('category', 'friend', models.ForeignKey('sites.Site', models.CASCADE)),
        migrations.AddField('category', 'session', models.ForeignKey(to='sessions.Session', on_delete=models.CASCADE)),
        migrations.AddField('category', 'pk_ref', models.ForeignKey(to='shop.Product', on_delete=models.CASCADE, to_field='sku')),
        migrations.AddField('category', 'mystery', models.ForeignKey(to=get_model(), on_delete=models.CASCADE)),
        build_more(),
        UNKNOWN,
        migrations.SeparateDatabaseAndState(
            state_operations=[migrations.AddField('code', 'extra', models.IntegerField(null=True))],
            database_operations=[],
        ),
    ]
