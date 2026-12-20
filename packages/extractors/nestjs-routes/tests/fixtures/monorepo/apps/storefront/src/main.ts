import { VersioningType } from '@nestjs/common';
import { NestFactory } from '@nestjs/core';
import { StorefrontModule } from './storefront.module';

async function bootstrap() {
  const app = await NestFactory.create(StorefrontModule);
  app.setGlobalPrefix('store', { exclude: [{ path: 'catalog/docs', method: RequestMethod.GET }, 'products/legacy/(.*)'] });
  app.enableVersioning({ type: VersioningType.HEADER, header: 'X-API-Version', defaultVersion: '1' });
  await app.listen(3000);
}

void bootstrap();
