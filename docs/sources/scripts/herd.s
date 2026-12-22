module herd;

int main(CHerd *self)
{
  long nCurrX, nCurrY, nDestX, nDestY;

  //CBScript *s = this;
  while (1)
  {
    this->Sleep(10000);

    self->GetPos(&nCurrX, &nCurrY);
    nDestX = GetRangedRnd(nCurrX - 10, nCurrX + 10);
    nDestY = GetRangedRnd(nCurrY - 10, nCurrY + 10);
    self->SetPos(nDestX, nDestY);
  }
  return 0;
};