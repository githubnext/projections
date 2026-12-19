import { NestFactory } from '@nestjs/core';
import { AdminModule } from './admin.module';

async function bootstrap() {
  const app = await NestFactory.create(AdminModule);
  app.setGlobalPrefix(process.env.ADMIN_PREFIX ?? 'admin');
  app.enableVersioning();
  await app.listen(3001);
}

void bootstrap();
