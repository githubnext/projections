import { NestFactory } from '@nestjs/core';
import { ReportsModule } from './reports.module';

async function bootstrap() {
  const app = await NestFactory.create(ReportsModule);
  // Set by the deployment: the source doesn't say what it is.
  app.setGlobalPrefix(process.env.REPORTS_PREFIX ?? 'reports');
  await app.listen(3002);
}

void bootstrap();
